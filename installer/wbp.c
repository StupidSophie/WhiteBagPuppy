/*
 * White Bag Puppy.exe: installs White Bag Puppy (with its own Java) into %LOCALAPPDATA%\WhiteBagPuppy, away from
 * OneDrive and protected folders, then starts it. Run it again to update; your settings and history are kept.
 *
 * It also leaves a small copy of itself there (this exe without the app inside), which the shortcuts open. That copy
 * runs Java inside its own process (jvm.dll), so Task Manager shows "White Bag Puppy" with the pup's icon instead of
 * "OpenJDK Platform binary".
 *
 * The app itself (WhiteBagPuppy.jar, the Java runtime, the icon) is a zip appended to this exe, followed by a
 * trailer: 32 bytes of version text, the zip's offset (8 bytes, little-endian) and the magic "WBPPAYL1".
 */
#define WIN32_LEAN_AND_MEAN
#ifndef UNICODE
#define UNICODE
#endif
#define _UNICODE
#include <windows.h>
#include <shellapi.h>
#include <shlobj.h>
#include <objbase.h>
#include <shobjidl.h>
#include <wchar.h>
#include <stdio.h>
#include <stdlib.h>
#include <jni.h>

#define APP L"White Bag Puppy"
#define MAGIC "WBPPAYL1"

static wchar_t self[MAX_PATH], selfDir[MAX_PATH], dest[MAX_PATH];

static void fail(const wchar_t *what) {
    wchar_t msg[2048];
    swprintf(msg, 2048, L"%ls\n\nIf this keeps happening, send a screenshot of this to whoever gave you the puppy.", what);
    MessageBoxW(NULL, msg, APP, MB_OK | MB_ICONWARNING);
}

static BOOL exists(const wchar_t *p) { return GetFileAttributesW(p) != INVALID_FILE_ATTRIBUTES; }

static void join(wchar_t *out, const wchar_t *a, const wchar_t *b) { swprintf(out, MAX_PATH, L"%ls\\%ls", a, b); }

/* Runs a command line hidden and waits for it. Returns its exit code (or -1). */
static DWORD run(wchar_t *cmd, const wchar_t *dir) {
    STARTUPINFOW si; PROCESS_INFORMATION pi;
    ZeroMemory(&si, sizeof si); si.cb = sizeof si; si.dwFlags = STARTF_USESHOWWINDOW; si.wShowWindow = SW_HIDE;
    if (!CreateProcessW(NULL, cmd, NULL, NULL, FALSE, CREATE_NO_WINDOW, NULL, dir, &si, &pi)) return (DWORD)-1;
    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD code = (DWORD)-1;
    GetExitCodeProcess(pi.hProcess, &code);
    CloseHandle(pi.hThread); CloseHandle(pi.hProcess);
    return code;
}

/* Copies or deletes files/folders with Explorer's own copier (folders included), quietly. */
static BOOL shellOp(UINT op, const wchar_t *from, const wchar_t *to) {
    wchar_t f[MAX_PATH + 2] = {0}, t[MAX_PATH + 2] = {0};
    wcsncpy(f, from, MAX_PATH);
    if (to) wcsncpy(t, to, MAX_PATH);
    SHFILEOPSTRUCTW s; ZeroMemory(&s, sizeof s);
    s.wFunc = op; s.pFrom = f; s.pTo = to ? t : NULL;
    s.fFlags = FOF_NO_UI | FOF_NOCONFIRMMKDIR;
    return SHFileOperationW(&s) == 0 && !s.fAnyOperationsAborted;
}

static BOOL readFileText(const wchar_t *p, char *buf, DWORD size) {
    HANDLE h = CreateFileW(p, GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE, NULL, OPEN_EXISTING, 0, NULL);
    if (h == INVALID_HANDLE_VALUE) return FALSE;
    DWORD n = 0; BOOL ok = ReadFile(h, buf, size - 1, &n, NULL); CloseHandle(h);
    buf[ok ? n : 0] = 0;
    return ok;
}

static void writeFileText(const wchar_t *p, const char *text) {
    HANDLE h = CreateFileW(p, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, NULL);
    if (h == INVALID_HANDLE_VALUE) return;
    DWORD n; WriteFile(h, text, (DWORD)strlen(text), &n, NULL); CloseHandle(h);
}

static ULONGLONG mtime(const wchar_t *p) {
    WIN32_FILE_ATTRIBUTE_DATA d;
    if (!GetFileAttributesExW(p, GetFileExInfoStandard, &d)) return 0;
    return ((ULONGLONG)d.ftLastWriteTime.dwHighDateTime << 32) | d.ftLastWriteTime.dwLowDateTime;
}

/* Reads the trailer: the version text and where the zip starts. */
static BOOL payload(char version[33], ULONGLONG *offset, ULONGLONG *end) {
    HANDLE h = CreateFileW(self, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    if (h == INVALID_HANDLE_VALUE) return FALSE;
    LARGE_INTEGER size; GetFileSizeEx(h, &size);
    BOOL ok = FALSE;
    if (size.QuadPart > 48) {
        LARGE_INTEGER pos; pos.QuadPart = size.QuadPart - 48;
        unsigned char t[48]; DWORD n = 0;
        if (SetFilePointerEx(h, pos, NULL, FILE_BEGIN) && ReadFile(h, t, 48, &n, NULL) && n == 48 && memcmp(t + 40, MAGIC, 8) == 0) {
            memcpy(version, t, 32); version[32] = 0;
            ULONGLONG o = 0; for (int i = 7; i >= 0; i--) o = (o << 8) | t[32 + i];
            *offset = o; *end = (ULONGLONG)size.QuadPart - 48;
            ok = o < *end;
        }
    }
    CloseHandle(h);
    return ok;
}

/* Copies the appended zip into its own file. */
static BOOL extractZip(const wchar_t *zip, ULONGLONG from, ULONGLONG to) {
    HANDLE in = CreateFileW(self, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    if (in == INVALID_HANDLE_VALUE) return FALSE;
    HANDLE out = CreateFileW(zip, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, NULL);
    if (out == INVALID_HANDLE_VALUE) { CloseHandle(in); return FALSE; }
    LARGE_INTEGER pos; pos.QuadPart = (LONGLONG)from;
    SetFilePointerEx(in, pos, NULL, FILE_BEGIN);
    static char buf[1 << 20];
    ULONGLONG left = to - from; BOOL ok = TRUE;
    while (left > 0 && ok) {
        DWORD want = left > sizeof buf ? (DWORD)sizeof buf : (DWORD)left, n = 0, w = 0;
        ok = ReadFile(in, buf, want, &n, NULL) && n > 0 && WriteFile(out, buf, n, &w, NULL) && w == n;
        left -= n;
    }
    CloseHandle(in); CloseHandle(out);
    return ok;
}

/* Unzips with Windows' own tar.exe (Windows 10 1803+), or PowerShell on older Windows. */
static BOOL unzip(const wchar_t *zip, const wchar_t *into) {
    wchar_t sys[MAX_PATH], cmd[4096];
    GetSystemDirectoryW(sys, MAX_PATH);
    CreateDirectoryW(into, NULL);
    swprintf(cmd, 4096, L"\"%ls\\tar.exe\" -xf \"%ls\" -C \"%ls\"", sys, zip, into);
    if (run(cmd, into) == 0) return TRUE;
    swprintf(cmd, 4096, L"\"%ls\\WindowsPowerShell\\v1.0\\powershell.exe\" -NoProfile -ExecutionPolicy Bypass -Command "
             L"\"Expand-Archive -LiteralPath '%ls' -DestinationPath '%ls' -Force\"", sys, zip, into);
    return run(cmd, into) == 0;
}

/* Makes (or remakes) a shortcut that starts the app. */
static void shortcut(const wchar_t *lnk, const wchar_t *javaw, const wchar_t *args, const wchar_t *icon) {
    IShellLinkW *sl = NULL;
    if (FAILED(CoCreateInstance(&CLSID_ShellLink, NULL, CLSCTX_INPROC_SERVER, &IID_IShellLinkW, (void **)&sl))) return;
    sl->lpVtbl->SetPath(sl, javaw);
    sl->lpVtbl->SetArguments(sl, args);
    sl->lpVtbl->SetWorkingDirectory(sl, dest);
    sl->lpVtbl->SetIconLocation(sl, icon, 0);
    sl->lpVtbl->SetDescription(sl, L"White Bag Puppy");
    IPersistFile *pf = NULL;
    if (SUCCEEDED(sl->lpVtbl->QueryInterface(sl, &IID_IPersistFile, (void **)&pf))) {
        pf->lpVtbl->Save(pf, lnk, TRUE);
        pf->lpVtbl->Release(pf);
    }
    sl->lpVtbl->Release(sl);
}

/* Data files worth bringing over from an old White Bag Puppy folder. */
static BOOL isData(const wchar_t *name, BOOL dir) {
    if (dir) {
        const wchar_t *dirs[] = {L"backups", L"outbox", L"sounds", NULL};
        for (int i = 0; dirs[i]; i++) if (_wcsicmp(name, dirs[i]) == 0) return TRUE;
        return FALSE;
    }
    if (_wcsicmp(name, L"README.txt") == 0 || _wcsicmp(name, L"debug-start.txt") == 0) return FALSE;
    const wchar_t *dot = wcsrchr(name, L'.');
    if (!dot) return FALSE;
    const wchar_t *exts[] = {L".properties", L".txt", L".png", L".json", L".csv", NULL};
    for (int i = 0; exts[i]; i++) if (_wcsicmp(dot, exts[i]) == 0) return TRUE;
    return FALSE;
}

/* If this exe sits in an old White Bag Puppy folder, copy its settings and history across (once). */
static int migrate(void) {
    wchar_t oldProps[MAX_PATH], newProps[MAX_PATH], pattern[MAX_PATH];
    join(oldProps, selfDir, L"whitebag-notifier.properties");
    join(newProps, dest, L"whitebag-notifier.properties");
    if (_wcsicmp(selfDir, dest) == 0 || !exists(oldProps)) return 0;
    /* once the pup has logged anything here, this folder is the real one: leave it alone */
    wchar_t used[MAX_PATH];
    join(used, dest, L"loot-log.txt");
    if (exists(used)) return 0;
    DeleteFileW(newProps); /* settings from a first start with nothing in it yet */
    join(pattern, selfDir, L"*");
    WIN32_FIND_DATAW fd; HANDLE h = FindFirstFileW(pattern, &fd);
    if (h == INVALID_HANDLE_VALUE) return 0;
    int n = 0;
    do {
        if (wcscmp(fd.cFileName, L".") == 0 || wcscmp(fd.cFileName, L"..") == 0) continue;
        BOOL dir = (fd.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY) != 0;
        if (!isData(fd.cFileName, dir)) continue;
        wchar_t from[MAX_PATH], to[MAX_PATH];
        join(from, selfDir, fd.cFileName); join(to, dest, fd.cFileName);
        if (exists(to)) continue;
        if (dir ? shellOp(FO_COPY, from, dest) : CopyFileW(from, to, TRUE)) n++;
    } while (FindNextFileW(h, &fd));
    FindClose(h);
    return n;
}

/* Puts the new files in place: Java if it changed, the app if this one is newer than what's there. */
static BOOL install(const char *version) {
    wchar_t temp[MAX_PATH], zip[MAX_PATH], fresh[MAX_PATH], a[MAX_PATH], b[MAX_PATH];
    char x[4096], y[4096];
    GetTempPathW(MAX_PATH, temp);
    swprintf(zip, MAX_PATH, L"%lswbp-payload-%lu.zip", temp, GetCurrentProcessId());
    join(fresh, dest, L".new");
    shellOp(FO_DELETE, fresh, NULL);
    char v[33]; ULONGLONG off, end;
    if (!payload(v, &off, &end) || !extractZip(zip, off, end)) { fail(L"Couldn't read the app inside this file. Download it again?"); return FALSE; }
    if (!unzip(zip, fresh)) { DeleteFileW(zip); fail(L"Couldn't unpack the app."); return FALSE; }
    DeleteFileW(zip);

    /* Java: replace it only when it's a different version (it can't be replaced while the puppy is open) */
    join(a, fresh, L"runtime\\release"); join(b, dest, L"runtime\\release");
    if (!readFileText(b, y, sizeof y) || !readFileText(a, x, sizeof x) || strcmp(x, y) != 0) {
        join(b, dest, L"runtime");
        if (exists(b)) {
            /* moving it aside fails while the puppy is running from it, so nothing is half-deleted */
            wchar_t old[MAX_PATH];
            swprintf(old, MAX_PATH, L"%ls\\runtime-old-%lu", dest, GetTickCount());
            if (!MoveFileW(b, old)) {
                shellOp(FO_DELETE, fresh, NULL);
                fail(L"White Bag Puppy is still open. Close it completely, then open this again.");
                return FALSE;
            }
            shellOp(FO_DELETE, old, NULL);
        }
        join(a, fresh, L"runtime");
        if (!MoveFileW(a, b)) { shellOp(FO_DELETE, fresh, NULL); fail(L"Couldn't put Java in place."); return FALSE; }
    }
    /* the app: keep an update the puppy downloaded itself if it's newer than this one */
    join(a, fresh, L"WhiteBagPuppy.jar"); join(b, dest, L"WhiteBagPuppy.jar");
    if (!exists(b) || mtime(a) > mtime(b)) {
        if (!CopyFileW(a, b, FALSE)) {
            shellOp(FO_DELETE, fresh, NULL);
            fail(L"White Bag Puppy is still open. Close it completely, then open this again.");
            return FALSE;
        }
    }
    const wchar_t *small[] = {L"pup.ico", L"README.txt", NULL};
    for (int i = 0; small[i]; i++) { join(a, fresh, small[i]); join(b, dest, small[i]); CopyFileW(a, b, FALSE); }
    shellOp(FO_DELETE, fresh, NULL);
    join(b, dest, L"installed.txt");
    writeFileText(b, version);
    return TRUE;
}

/*
 * Npcap (the free driver that lets the pup see the game's traffic) can't be bundled: its licence doesn't allow it.
 * Returns TRUE to go on and start the pup, FALSE if the person went to install it first.
 */
static BOOL checkNpcap(void) {
    wchar_t sys[MAX_PATH], npcap[MAX_PATH], compat[MAX_PATH];
    GetSystemDirectoryW(sys, MAX_PATH);
    join(npcap, sys, L"Npcap\\wpcap.dll");
    join(compat, sys, L"wpcap.dll");
    if (exists(compat)) return TRUE; /* Npcap in WinPcap-compatible mode (or old WinPcap) */
    const wchar_t *msg = exists(npcap)
        ? L"Npcap is installed, but without \"WinPcap API-compatible mode\", so the pup can't see the game.\n\n"
          L"Run the Npcap installer again and tick \"Install Npcap in WinPcap API-compatible Mode\", then open White Bag Puppy again.\n\n"
          L"Open the Npcap download page now?"
        : L"White Bag Puppy needs Npcap, a free Windows driver that lets it see the game's traffic (Wireshark uses it too). "
          L"It isn't installed yet, and its licence doesn't let the pup include it.\n\n"
          L"Download it from npcap.com, and when installing tick \"Install Npcap in WinPcap API-compatible Mode\". "
          L"Then open White Bag Puppy again.\n\n"
          L"Open the Npcap download page now?\n(No = start the pup anyway)";
    if (MessageBoxW(NULL, msg, APP, MB_YESNO | MB_ICONINFORMATION) == IDYES) {
        ShellExecuteW(NULL, L"open", L"https://npcap.com/#download", NULL, NULL, SW_SHOWNORMAL);
        return FALSE;
    }
    return TRUE;
}

/* The Java settings the pup runs with (keep in step with Jvm.FLAGS in the app). The simple collector and the ratios
   keep it light and give unused memory back to Windows; no Direct3D for Java's drawing saves memory too. */
static const char *FLAGS[] = {"-Xms32m", "-XX:+UseSerialGC", "-XX:-ShrinkHeapInSteps", "-XX:NewRatio=4",
                              "-XX:MinHeapFreeRatio=10", "-XX:MaxHeapFreeRatio=20", "-XX:+UseStringDeduplication",
                              "-Dsun.java2d.d3d=false", NULL};
#define FLAGS_TEXT L"-Xms32m -XX:+UseSerialGC -XX:-ShrinkHeapInSteps -XX:NewRatio=4 -XX:MinHeapFreeRatio=10 -XX:MaxHeapFreeRatio=20 -XX:+UseStringDeduplication -Dsun.java2d.d3d=false"

/* Writes the small launcher (this exe up to where the app starts) into the install folder. */
static BOOL writeStub(const wchar_t *to, ULONGLONG size) {
    wchar_t tmp[MAX_PATH];
    swprintf(tmp, MAX_PATH, L"%ls.new", to);
    HANDLE in = CreateFileW(self, GENERIC_READ, FILE_SHARE_READ, NULL, OPEN_EXISTING, 0, NULL);
    if (in == INVALID_HANDLE_VALUE) return FALSE;
    HANDLE out = CreateFileW(tmp, GENERIC_WRITE, 0, NULL, CREATE_ALWAYS, 0, NULL);
    if (out == INVALID_HANDLE_VALUE) { CloseHandle(in); return FALSE; }
    static char buf[1 << 16];
    ULONGLONG left = size; BOOL ok = TRUE;
    while (left > 0 && ok) {
        DWORD want = left > sizeof buf ? (DWORD)sizeof buf : (DWORD)left, n = 0, w = 0;
        ok = ReadFile(in, buf, want, &n, NULL) && n > 0 && WriteFile(out, buf, n, &w, NULL) && w == n;
        left -= n;
    }
    CloseHandle(in); CloseHandle(out);
    /* if the pup is running from the old copy it can't be replaced: keep that one (it works the same) */
    if (!ok || !MoveFileExW(tmp, to, MOVEFILE_REPLACE_EXISTING)) { DeleteFileW(tmp); return exists(to); }
    return TRUE;
}

/* A path or setting for Java's options, in the system's code page (how Java reads them on Windows). */
static char *ansi(const wchar_t *w) {
    int n = WideCharToMultiByte(CP_ACP, 0, w, -1, NULL, 0, NULL, NULL);
    char *a = (char *)malloc(n > 0 ? n : 1);
    if (n > 0) WideCharToMultiByte(CP_ACP, 0, w, -1, a, n, NULL, NULL); else a[0] = 0;
    return a;
}

typedef jint (JNICALL *CreateJavaVM_t)(JavaVM **, void **, void *);
typedef struct { const wchar_t *home; const wchar_t *jar; int argc; wchar_t **argv; int code; } JavaRun;

/* Starts Java inside this process and runs the pup; returns when it closes. */
static DWORD WINAPI javaMain(LPVOID p) {
    JavaRun *r = (JavaRun *)p;
    wchar_t bin[MAX_PATH], dll[MAX_PATH], opt[MAX_PATH * 2];
    join(bin, r->home, L"runtime\\bin");
    join(dll, r->home, L"runtime\\bin\\server\\jvm.dll");
    SetDllDirectoryW(bin); /* Java's own DLLs sit next to it */
    HMODULE jvm = LoadLibraryW(dll);
    if (!jvm) { fail(L"Couldn't load Java (runtime\\bin\\server\\jvm.dll). Run the White Bag Puppy download again to repair it."); r->code = 1; return 1; }
    CreateJavaVM_t create = (CreateJavaVM_t)(void *)GetProcAddress(jvm, "JNI_CreateJavaVM");
    if (!create) { fail(L"That Java can't be started."); r->code = 1; return 1; }

    JavaVMOption options[16]; int n = 0;
    for (int i = 0; FLAGS[i]; i++) options[n++].optionString = (char *)FLAGS[i];
    options[n++].optionString = "--enable-native-access=ALL-UNNAMED";
    swprintf(opt, MAX_PATH * 2, L"-Djava.class.path=%ls", r->jar); options[n++].optionString = ansi(opt);
    swprintf(opt, MAX_PATH * 2, L"-Dwbp.launcher=%ls", self); options[n++].optionString = ansi(opt);
    options[n++].optionString = "-Dsun.java.command=whitebag.WhiteBagNotifier";
    for (int i = 0; i < n; i++) options[i].extraInfo = NULL;
    JavaVMInitArgs args; args.version = JNI_VERSION_10; args.nOptions = n; args.options = options; args.ignoreUnrecognized = JNI_FALSE;

    JavaVM *vm = NULL; JNIEnv *env = NULL;
    if (create(&vm, (void **)&env, &args) != JNI_OK) { fail(L"Java didn't start."); r->code = 1; return 1; }
    jclass main = (*env)->FindClass(env, "whitebag/WhiteBagNotifier");
    jmethodID m = main ? (*env)->GetStaticMethodID(env, main, "main", "([Ljava/lang/String;)V") : NULL;
    if (!m) { (*env)->ExceptionDescribe(env); fail(L"WhiteBagPuppy.jar looks broken. Run the White Bag Puppy download again to repair it."); r->code = 1; return 1; }
    jclass str = (*env)->FindClass(env, "java/lang/String");
    jobjectArray jargs = (*env)->NewObjectArray(env, r->argc, str, NULL);
    for (int i = 0; i < r->argc; i++) {
        jstring s = (*env)->NewString(env, (const jchar *)r->argv[i], (jsize)wcslen(r->argv[i]));
        (*env)->SetObjectArrayElement(env, jargs, i, s);
    }
    (*env)->CallStaticVoidMethod(env, main, m, jargs);
    if ((*env)->ExceptionCheck(env)) { (*env)->ExceptionDescribe(env); r->code = 1; }
    (*vm)->DetachCurrentThread(vm);
    (*vm)->DestroyJavaVM(vm); /* waits for the window to close */
    return 0;
}

/* Runs the pup from this folder, inside this process (on a thread with a roomy stack, like Java's own launcher). */
static int runHere(const wchar_t *home) {
    JavaRun r; wchar_t jar[MAX_PATH];
    join(jar, home, L"WhiteBagPuppy.jar");
    r.home = home; r.jar = jar; r.code = 0;
    int argc = 0; wchar_t **argv = CommandLineToArgvW(GetCommandLineW(), &argc);
    r.argc = argc > 1 ? argc - 1 : 0; r.argv = argv ? argv + 1 : NULL;
    SetCurrentDirectoryW(home);
    HANDLE t = CreateThread(NULL, 8 << 20, javaMain, &r, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL);
    if (!t) { fail(L"Couldn't start White Bag Puppy."); return 1; }
    WaitForSingleObject(t, INFINITE);
    CloseHandle(t);
    return r.code;
}

int WINAPI wWinMain(HINSTANCE inst, HINSTANCE prev, PWSTR cmdLine, int show) {
    (void)inst; (void)prev; (void)show;
    GetModuleFileNameW(NULL, self, MAX_PATH);
    wcscpy(selfDir, self);
    wchar_t *slash = wcsrchr(selfDir, L'\\'); if (slash) *slash = 0;

    /* the small copy in the install folder: no app inside, just run the pup from here */
    {
        char v0[33]; ULONGLONG o0, e0;
        wchar_t j0[MAX_PATH], r0[MAX_PATH];
        join(j0, selfDir, L"WhiteBagPuppy.jar"); join(r0, selfDir, L"runtime\\bin\\server\\jvm.dll");
        if (!payload(v0, &o0, &e0) && exists(j0) && exists(r0)) return runHere(selfDir);
    }

    wchar_t local[MAX_PATH];
    if (!GetEnvironmentVariableW(L"LOCALAPPDATA", local, MAX_PATH)) { fail(L"Can't find your AppData folder."); return 1; }
    join(dest, local, L"WhiteBagPuppy");
    CreateDirectoryW(dest, NULL);

    char version[33]; ULONGLONG off, end;
    if (!payload(version, &off, &end)) { fail(L"This file is incomplete. Download White Bag Puppy.exe again."); return 1; }

    wchar_t javaw[MAX_PATH], jar[MAX_PATH], mark[MAX_PATH], icon[MAX_PATH];
    join(javaw, dest, L"runtime\\bin\\javaw.exe");
    join(jar, dest, L"WhiteBagPuppy.jar");
    join(mark, dest, L"installed.txt");
    join(icon, dest, L"pup.ico");
    char had[64] = {0};
    BOOL fresh = !exists(mark);
    if (!readFileText(mark, had, sizeof had) || strcmp(had, version) != 0 || !exists(javaw) || !exists(jar)) {
        if (!install(version)) return 1;
    }
    int moved = migrate();

    /* shortcuts on the Desktop and in the Start menu (made each time, so they always point here) */
    /* the small launcher the shortcuts open (Task Manager shows it as White Bag Puppy); plain Java if it can't be made */
    wchar_t stub[MAX_PATH], args[MAX_PATH * 2];
    join(stub, dest, APP L".exe");
    BOOL haveStub = writeStub(stub, off);
    if (haveStub) args[0] = 0;
    else swprintf(args, MAX_PATH * 2, FLAGS_TEXT L" --enable-native-access=ALL-UNNAMED -jar \"%ls\"", jar);
    CoInitialize(NULL);
    wchar_t folder[MAX_PATH], lnk[MAX_PATH];
    if (SUCCEEDED(SHGetFolderPathW(NULL, CSIDL_DESKTOPDIRECTORY, NULL, 0, folder))) {
        join(lnk, folder, APP L".lnk"); shortcut(lnk, haveStub ? stub : javaw, args, icon);
    }
    if (SUCCEEDED(SHGetFolderPathW(NULL, CSIDL_PROGRAMS, NULL, 0, folder))) {
        join(lnk, folder, APP L".lnk"); shortcut(lnk, haveStub ? stub : javaw, args, icon);
    }
    CoUninitialize();

    if (fresh) {
        wchar_t msg[2048];
        swprintf(msg, 2048, L"White Bag Puppy is installed in\n%ls\n\nThere's a White Bag Puppy shortcut on your Desktop and in the Start menu: "
                 L"use that from now on. You can delete this file.%ls", dest,
                 moved ? L"\n\nYour settings and history were copied over from this folder." : L"");
        MessageBoxW(NULL, msg, APP, MB_OK | MB_ICONINFORMATION);
    }

    if (!checkNpcap()) return 0;

    /* start it: the small launcher if there is one, else plain Java */
    wchar_t cmd[8192];
    if (haveStub) swprintf(cmd, 8192, L"\"%ls\" %ls", stub, cmdLine ? cmdLine : L"");
    else swprintf(cmd, 8192, L"\"%ls\" %ls %ls", javaw, args, cmdLine ? cmdLine : L"");
    STARTUPINFOW si; PROCESS_INFORMATION pi;
    ZeroMemory(&si, sizeof si); si.cb = sizeof si;
    if (!CreateProcessW(NULL, cmd, NULL, NULL, FALSE, 0, NULL, dest, &si, &pi)) {
        fail(L"Couldn't start White Bag Puppy.");
        return 1;
    }
    CloseHandle(pi.hThread); CloseHandle(pi.hProcess);
    return 0;
}
