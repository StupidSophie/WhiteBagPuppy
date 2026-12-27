package whitebag;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.security.MessageDigest;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;
import java.util.Locale;
import java.util.zip.ZipFile;

/**
 * Installs an update by itself: downloads the new WhiteBagPuppy.jar from the GitHub release, checks it really is the pup,
 * then hands over to a tiny script that waits for this app to close, swaps the jar (keeping the old one as
 * WhiteBagPuppy.jar.old (or WhiteBagPup.jar.old)) and opens the new version.
 */
final class Updater {
    private Updater() {
    }

    /** The program arguments the app was started with (passed on to the new version). */
    static volatile String[] launchArgs = new String[0];

    /** The jar this app is running from, or null (started from VS Code or the like: nothing to replace). */
    static File runningJar() {
        try {
            File f = new File(Updater.class.getProtectionDomain().getCodeSource().getLocation().toURI());
            return f.isFile() && f.getName().toLowerCase(Locale.ROOT).endsWith(".jar") ? f : null;
        } catch (Exception e) {
            return null;
        }
    }

    /** Downloads {@code url} next to {@code jar} as jar.download, and checks it's a White Bag Puppy jar. */
    static File download(String url, File jar) throws IOException {
        File out = new File(jar.getParentFile(), jar.getName() + ".download");
        HttpURLConnection c = open(url);
        int redirects = 0;
        while (c.getResponseCode() / 100 == 3 && redirects++ < 5) { // GitHub hands the file over from another address
            String next = c.getHeaderField("Location");
            c.disconnect();
            c = open(next);
        }
        if (c.getResponseCode() != 200) throw new IOException(host(url) + " answered HTTP " + c.getResponseCode());
        MessageDigest sha = sha256();
        try (InputStream in = c.getInputStream(); OutputStream o = new FileOutputStream(out)) {
            byte[] buf = new byte[65536];
            int r;
            long total = 0;
            while ((r = in.read(buf)) > 0) {
                o.write(buf, 0, r);
                sha.update(buf, 0, r);
                total += r;
                if (total > 100L * 1024 * 1024) throw new IOException("the download is far too big");
            }
        }
        if (!matches(UpdateCheck.sha256For(url), sha)) {
            out.delete();
            throw new IOException("the download didn't match its checksum, so it wasn't installed");
        }
        try (ZipFile z = new ZipFile(out)) {
            if (z.getEntry("whitebag/WhiteBagNotifier.class") == null) throw new IOException("that file isn't White Bag Puppy");
        } catch (IOException e) {
            out.delete();
            throw new IOException("the download isn't a working White Bag Puppy (" + e.getMessage() + ")");
        }
        return out;
    }

    static final String LAUNCHER = "White Bag Puppy.exe";
    /** The launcher's name in a release (GitHub turns spaces into dots, so it goes up without them). */
    static final String LAUNCHER_ASSET = "WhiteBagPuppyLauncher.exe";

    /**
     * Also fetches the small White Bag Puppy.exe launcher from the same release (next to the jar, as
     * "White Bag Puppy.exe.download"), when the pup was installed by White Bag Puppy.exe. The update script puts it in
     * place once the pup has closed. Null if there isn't one or it doesn't look right: the update goes on without it.
     */
    static File downloadLauncher(String jarUrl, File jar) {
        try {
            File dir = jar.getAbsoluteFile().getParentFile();
            if (!windows() || jarUrl == null || !new File(dir, "runtime\\bin\\server\\jvm.dll").isFile()) return null;
            int slash = jarUrl.lastIndexOf('/');
            if (slash < 0) return null;
            String url = jarUrl.substring(0, slash + 1) + LAUNCHER_ASSET;
            File out = new File(dir, LAUNCHER + ".download");
            HttpURLConnection c = open(url);
            int redirects = 0;
            while (c.getResponseCode() / 100 == 3 && redirects++ < 5) {
                String next = c.getHeaderField("Location");
                c.disconnect();
                c = open(next);
            }
            if (c.getResponseCode() != 200) return null;   // an older release without it
            MessageDigest sha = sha256();
            try (InputStream in = c.getInputStream(); OutputStream o = new FileOutputStream(out)) {
                byte[] buf = new byte[65536];
                int r;
                long total = 0;
                while ((r = in.read(buf)) > 0) {
                    o.write(buf, 0, r);
                    sha.update(buf, 0, r);
                    total += r;
                    if (total > 5L * 1024 * 1024) throw new IOException("too big for the launcher");
                }
            }
            if (!matches(UpdateCheck.sha256For(url), sha) || !looksLikeLauncher(Files.readAllBytes(out.toPath()))) {
                out.delete();
                return null;
            }
            return out;
        } catch (Exception e) {
            return null;
        }
    }

    /**
     * When the pup was opened the old way (plain Java, from a folder White Bag Puppy.exe installed): fetches the
     * launcher from this version's own release if it isn't there yet, and moves the pup's shortcuts over to it, so
     * from the next start Task Manager shows White Bag Puppy. In the background; does nothing anywhere else. Needed
     * once: an update is done by the version being replaced, and versions before this one don't know the launcher.
     */
    static void adoptLauncher(String repo) {
        if (!windows() || Jvm.launcher() != null) return;
        File jar = runningJar();
        if (jar == null) return;
        File dir = jar.getAbsoluteFile().getParentFile();
        if (!new File(dir, "runtime\\bin\\server\\jvm.dll").isFile()) return;
        Thread t = new Thread(() -> {
            try {
                File exe = new File(dir, LAUNCHER);
                if (!exe.isFile()) {
                    File got = UpdateCheck.DEFAULT_REPO.equalsIgnoreCase(repo)
                            ? downloadLauncher(UpdateCheck.FEED_DOWNLOADS + UpdateCheck.VERSION + "/x.jar", jar) : null;
                    if (got == null) got = downloadLauncher("https://github.com/" + repo + "/releases/download/" + UpdateCheck.VERSION + "/x.jar", jar);
                    if (got == null || !got.renameTo(exe)) return;
                }
                File script = new File(dir, "adopt-launcher.ps1");
                Files.write(script.toPath(), (launcherScript(dir) + "Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force\r\n")
                        .getBytes(StandardCharsets.UTF_8));
                new ProcessBuilder("powershell.exe", "-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass",
                        "-File", script.getAbsolutePath()).directory(dir).start();
            } catch (Exception ignored) {
            }
        }, "adopt launcher");
        t.setDaemon(true);
        t.setPriority(Thread.MIN_PRIORITY);
        t.start();
    }

    /** A Windows program, small, and the launcher alone (not the whole installer, which carries the app inside). */
    static boolean looksLikeLauncher(byte[] b) {
        if (b == null || b.length < 4096 || b.length > 5 * 1024 * 1024 || b[0] != 'M' || b[1] != 'Z') return false;
        byte[] magic = "WBPPAYL1".getBytes(StandardCharsets.US_ASCII);
        boolean installer = true;
        for (int i = 0; i < magic.length; i++) installer &= b[b.length - magic.length + i] == magic[i];
        return !installer;
    }

    /** The PowerShell that puts a downloaded launcher in place and moves the pup's shortcuts over to it; sets $exe. */
    static String launcherScript(File dir) {
        StringBuilder s = new StringBuilder();
        s.append("$dir = ").append(ps(dir.getAbsolutePath())).append("\r\n");
        s.append("$exe = Join-Path $dir ").append(ps(LAUNCHER)).append("\r\n");
        s.append("$newExe = $exe + '.download'\r\n");
        s.append("if (Test-Path -LiteralPath $newExe) {\r\n");
        s.append("  for ($i = 0; $i -lt 30; $i++) { try { Move-Item -LiteralPath $newExe -Destination $exe -Force -ErrorAction Stop; break }"
                + " catch { Start-Sleep -Milliseconds 500 } }\r\n");
        s.append("}\r\n");
        s.append("if ((Test-Path -LiteralPath $exe) -and (Test-Path -LiteralPath (Join-Path $dir 'runtime\\bin\\server\\jvm.dll'))) {\r\n");
        s.append("  $javaw = Join-Path $dir 'runtime\\bin\\javaw.exe'\r\n");
        s.append("  $ws = New-Object -ComObject WScript.Shell\r\n");
        s.append("  $links = @(@((Join-Path ([Environment]::GetFolderPath('Desktop')) 'White Bag Puppy.lnk'), ''),"
                + " @((Join-Path ([Environment]::GetFolderPath('Programs')) 'White Bag Puppy.lnk'), ''),"
                + " @((Join-Path ([Environment]::GetFolderPath('Startup')) 'White Bag Puppy.lnk'), '--startup'))\r\n");
        s.append("  foreach ($l in $links) {\r\n");
        s.append("    if (Test-Path -LiteralPath $l[0]) {\r\n");
        s.append("      $s = $ws.CreateShortcut($l[0])\r\n");
        // only shortcuts that open this pup's own Java: anything you made yourself is left alone
        s.append("      if ($s.TargetPath -ieq $javaw) { $s.TargetPath = $exe; $s.Arguments = $l[1]; $s.WorkingDirectory = $dir;"
                + " $s.IconLocation = (Join-Path $dir 'pup.ico'); $s.Save() }\r\n");
        s.append("    }\r\n");
        s.append("  }\r\n");
        s.append("}\r\n");
        return s.toString();
    }

    private static MessageDigest sha256() throws IOException {
        try {
            return MessageDigest.getInstance("SHA-256");
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new IOException(e);
        }
    }

    /** True when no checksum is expected (a GitHub download), or the file's matches it. */
    static boolean matches(String want, MessageDigest got) {
        if (want == null) return true;
        StringBuilder hex = new StringBuilder();
        for (byte b : got.digest()) hex.append(String.format("%02x", b & 0xff));
        return want.equalsIgnoreCase(hex.toString());
    }

    private static String host(String url) {
        try {
            return new URL(url).getHost().replace("api.", "").replace("www.", "");
        } catch (Exception e) {
            return "the server";
        }
    }

    private static HttpURLConnection open(String url) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setInstanceFollowRedirects(false);
        c.setConnectTimeout(15000);
        c.setReadTimeout(60000);
        c.setRequestProperty("User-Agent", "WhiteBagPuppy");
        c.setRequestProperty("Accept", "application/octet-stream");
        return c;
    }

    private static String pid() {
        String n = java.lang.management.ManagementFactory.getRuntimeMXBean().getName(); // "1234@host"
        int at = n.indexOf('@');
        return at > 0 ? n.substring(0, at) : n;
    }

    private static boolean windows() {
        return System.getProperty("os.name", "").toLowerCase(Locale.ROOT).contains("win");
    }

    /** The Java that runs the new version: javaw on Windows (no black window), else java. */
    private static String javaExe() {
        File home = new File(System.getProperty("java.home"), "bin");
        File w = new File(home, windows() ? "javaw.exe" : "java");
        return w.isFile() ? w.getAbsolutePath() : (windows() ? "javaw" : "java");
    }

    private static String ps(String s) {
        return "'" + s.replace("'", "''") + "'";
    }

    private static String sh(String s) {
        return "'" + s.replace("'", "'\\''") + "'";
    }

    /**
     * Writes and starts the script that swaps {@code downloaded} (null: nothing, just restart) in for {@code jar} once this app has closed and opens
     * the new version. The caller then closes the app.
     */
    static void handOver(File jar, File downloaded) throws IOException {
        handOver(jar, downloaded, true);
    }

    /** As above; with {@code relaunch} false the new version is just put in place, for next time the pup is opened. */
    static void handOver(File jar, File downloaded, boolean relaunch) throws IOException {
        File dir = jar.getAbsoluteFile().getParentFile();
        String work = new File(".").getAbsoluteFile().getParent();
        List<String> args = new ArrayList<>();
        for (String a : launchArgs) args.add(a);
        if (windows()) {
            StringBuilder s = new StringBuilder();
            s.append("$ErrorActionPreference = 'SilentlyContinue'\r\n");
            s.append("Wait-Process -Id ").append(pid()).append(" -Timeout 60\r\n");
            s.append("Start-Sleep -Milliseconds 700\r\n");
            s.append("$jar = ").append(ps(jar.getAbsolutePath())).append("\r\n");
            if (downloaded != null) {
                s.append("$new = ").append(ps(downloaded.getAbsolutePath())).append("\r\n");
                s.append("for ($i = 0; $i -lt 30; $i++) {\r\n");
                s.append("  try { Copy-Item -LiteralPath $jar -Destination ($jar + '.old') -Force -ErrorAction Stop;"
                        + " Move-Item -LiteralPath $new -Destination $jar -Force -ErrorAction Stop; break } catch { Start-Sleep -Milliseconds 500 }\r\n");
                s.append("}\r\n");
            }
            // the White Bag Puppy.exe launcher: put a new one in place (downloaded with the update), and point the
            // shortcuts that still open plain Java at it, so Task Manager shows the pup's name from now on
            s.append(launcherScript(dir));
            StringBuilder argList = new StringBuilder("@(");
            for (String f : Jvm.FLAGS) argList.append(ps(f)).append(", ");
            argList.append("'-jar', ('\"' + $jar + '\"')");
            for (String a : args) argList.append(", ").append(ps("\"" + a.replace("\"", "") + "\""));
            argList.append(")");
            if (relaunch) {
                // through the launcher when it's there (Java runs inside it, so Task Manager shows the pup's name)
                s.append("if (Test-Path -LiteralPath $exe) { Start-Process -FilePath $exe");
                if (!args.isEmpty()) {
                    StringBuilder exeArgs = new StringBuilder("@(");
                    for (int i = 0; i < args.size(); i++) exeArgs.append(i == 0 ? "" : ", ").append(ps("\"" + args.get(i).replace("\"", "") + "\""));
                    s.append(" -ArgumentList ").append(exeArgs).append(")");
                }
                s.append(" -WorkingDirectory ").append(ps(work)).append(" }\r\n");
                s.append("else { Start-Process -FilePath ").append(ps(javaExe())).append(" -ArgumentList ").append(argList)
                        .append(" -WorkingDirectory ").append(ps(work)).append(" }\r\n");
            }
            s.append("Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force\r\n");
            File script = new File(dir, "update-pup.ps1");
            Files.write(script.toPath(), s.toString().getBytes(StandardCharsets.UTF_8));
            new ProcessBuilder("powershell.exe", "-NoProfile", "-WindowStyle", "Hidden", "-ExecutionPolicy", "Bypass",
                    "-File", script.getAbsolutePath()).directory(dir).start();
        } else {
            StringBuilder s = new StringBuilder("#!/bin/sh\n");
            s.append("while kill -0 ").append(pid()).append(" 2>/dev/null; do sleep 1; done\n");
            if (downloaded != null) {
                s.append("cp -f ").append(sh(jar.getAbsolutePath())).append(' ').append(sh(jar.getAbsolutePath() + ".old")).append('\n');
                s.append("mv -f ").append(sh(downloaded.getAbsolutePath())).append(' ').append(sh(jar.getAbsolutePath())).append('\n');
            }
            if (relaunch) {
                s.append("cd ").append(sh(work)).append(" && nohup ").append(sh(javaExe())).append(' ').append(Jvm.flagsText()).append(" -jar ").append(sh(jar.getAbsolutePath()));
                for (String a : args) s.append(' ').append(sh(a));
                s.append(" >/dev/null 2>&1 &\n");
            }
            s.append("rm -f \"$0\"\n");
            File script = new File(dir, "update-pup.sh");
            Files.write(script.toPath(), s.toString().getBytes(StandardCharsets.UTF_8));
            new ProcessBuilder("sh", script.getAbsolutePath()).directory(dir).start();
        }
    }
}
