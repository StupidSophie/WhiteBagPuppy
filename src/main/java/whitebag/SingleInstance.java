package whitebag;

import java.io.BufferedReader;
import java.io.InputStreamReader;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.nio.charset.StandardCharsets;

/**
 * Only one pup at a time (2.34.3). The running pup listens on a local port (this computer only); opening the pup again
 * asks it to come to the front (out of the tray or the taskbar) and then closes, instead of starting a second copy.
 * A copy started by Windows at sign-in (--startup) just closes quietly if one is already running.
 */
final class SingleInstance {
    private SingleInstance() {
    }

    /** A fixed port on 127.0.0.1 that only White Bag Puppy uses. */
    private static final int PORT = 47391;
    private static final String HELLO = "white-bag-puppy";
    private static ServerSocket server;
    /** What to do when another copy asks the running one to show itself. Set once the window exists. */
    static volatile Runnable onShow;
    /** A request that came in before the window was ready. */
    private static volatile boolean pendingShow;

    /**
     * True if this copy should go on starting; false if another pup is running (it has been asked to come to the front,
     * unless {@code quiet}), so this copy should close.
     */
    static boolean claim(boolean quiet) {
        for (int attempt = 0; attempt < 10; attempt++) {
            if (listen()) return true;
            String answer = knock(quiet ? "hello" : "show");
            if (HELLO.equals(answer)) return false; // the other pup is there and heard us
            // something else has the port, or the other pup is closing (a restart or an update): wait a moment
            try {
                Thread.sleep(500);
            } catch (InterruptedException e) {
                return true;
            }
        }
        return true; // couldn't tell: start anyway rather than not at all
    }

    private static boolean listen() {
        try {
            ServerSocket s = new ServerSocket();
            s.setReuseAddress(false);
            s.bind(new InetSocketAddress(InetAddress.getLoopbackAddress(), PORT));
            server = s;
            Thread t = new Thread(SingleInstance::serve, "single instance");
            t.setDaemon(true);
            t.start();
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    private static void serve() {
        while (server != null && !server.isClosed()) {
            try (Socket c = server.accept()) {
                c.setSoTimeout(2000);
                String line = new BufferedReader(new InputStreamReader(c.getInputStream(), StandardCharsets.UTF_8)).readLine();
                OutputStream out = c.getOutputStream();
                out.write((HELLO + "\n").getBytes(StandardCharsets.UTF_8));
                out.flush();
                if ("show".equals(line)) {
                    Runnable r = onShow;
                    if (r != null) javax.swing.SwingUtilities.invokeLater(r);
                    else pendingShow = true;
                }
            } catch (Exception ignored) {
            }
        }
    }

    /** Sends a word to the running pup; its answer, or null if nobody answered. */
    private static String knock(String word) {
        try (Socket s = new Socket()) {
            s.connect(new InetSocketAddress(InetAddress.getLoopbackAddress(), PORT), 1500);
            s.setSoTimeout(2000);
            s.getOutputStream().write((word + "\n").getBytes(StandardCharsets.UTF_8));
            s.getOutputStream().flush();
            return new BufferedReader(new InputStreamReader(s.getInputStream(), StandardCharsets.UTF_8)).readLine();
        } catch (Exception e) {
            return null;
        }
    }

    /** Called once the window can be shown: runs a request that came in early. */
    static void ready(Runnable show) {
        onShow = show;
        if (pendingShow) {
            pendingShow = false;
            javax.swing.SwingUtilities.invokeLater(show);
        }
    }
}
