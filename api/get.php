<?php
require_once __DIR__ . "/db.php";

header("Content-Type: application/json");
header("Access-Control-Allow-Origin: *");
header("Access-Control-Allow-Methods: GET, OPTIONS");
header("Access-Control-Allow-Headers: Content-Type");

if ($_SERVER["REQUEST_METHOD"] === "OPTIONS") {
    exit;
}

$id = $_GET["id"] ?? null;
if (!$id || !preg_match("/^[a-zA-Z0-9]+$/", $id)) {
    http_response_code(400);
    echo json_encode(["error" => "Invalid ID"]);
    exit;
}

$db = Database::get();

try {
    $stmt = $db->prepare("SELECT * FROM pastes WHERE id = :id");
    $stmt->execute([":id" => $id]);
    $paste = $stmt->fetch(PDO::FETCH_ASSOC);

    if (!$paste) {
        http_response_code(404);
        echo json_encode(["error" => "Paste not found or expired"]);
        exit;
    }

    if ($paste["expires_at"] < time()) {
        $stmt = $db->prepare("DELETE FROM pastes WHERE id = :id");
        $stmt->execute([":id" => $id]);
        http_response_code(404);
        echo json_encode(["error" => "Paste not found or expired"]);
        exit;
    }

    $response_data = [
        "data" => json_decode($paste["data"], true),
        "burnAfterRead" => (bool)$paste["burn_after_read"],
        "hasPassword" => (bool)$paste["has_password"],
        "created" => $paste["created"]
    ];

    if ($paste["burn_after_read"]) {
        $stmt = $db->prepare("DELETE FROM pastes WHERE id = :id");
        $stmt->execute([":id" => $id]);
    } else {
        $new_views = $paste["views"] + 1;
        $stmt = $db->prepare("UPDATE pastes SET views = :views WHERE id = :id");
        $stmt->execute([":views" => $new_views, ":id" => $id]);
    }

    echo json_encode($response_data);

} catch (PDOException $e) {
    http_response_code(500);
    echo json_encode(["error" => "Server error", "message" => $e->getMessage()]);
}
