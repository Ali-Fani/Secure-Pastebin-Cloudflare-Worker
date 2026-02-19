<?php
class Database {
    private static $db = null;

    public static function get() {
        if (self::$db === null) {
            $storageDir = __DIR__ . "/../data";
            if (!is_dir($storageDir)) {
                mkdir($storageDir, 0777, true);
            }
            $dbPath = $storageDir . "/pastebin.sqlite";
            self::$db = new PDO("sqlite:$dbPath");
            self::$db->setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION);
            self::init();
        }
        return self::$db;
    }

    private static function init() {
        self::$db->exec("CREATE TABLE IF NOT EXISTS pastes (
            id TEXT PRIMARY KEY,
            data TEXT NOT NULL,
            created INTEGER NOT NULL,
            expires_at INTEGER NOT NULL,
            burn_after_read INTEGER DEFAULT 0,
            has_password INTEGER DEFAULT 0,
            views INTEGER DEFAULT 0
        )");
        self::$db->exec("CREATE INDEX IF NOT EXISTS idx_expires_at ON pastes(expires_at)");
    }

    public static function cleanup() {
        $db = self::get();
        $stmt = $db->prepare("DELETE FROM pastes WHERE expires_at < :now");
        $stmt->execute([":now" => time()]);
        return $stmt->rowCount();
    }
}
