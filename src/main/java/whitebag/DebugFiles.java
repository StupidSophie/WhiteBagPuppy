package whitebag;

/**
 * 2.34.28: the troubleshooting files (lag and memory reports, dye, collection, title, item, pet, puzzle and death-notice
 * debug files) are only written when "Save debug files" is ticked on Settings. Off by default: less disk writing on
 * slow PCs. Crash reports, freeze reports and the debug info you save yourself are always written.
 */
final class DebugFiles {
    private DebugFiles() {
    }

    static volatile boolean on;
}
