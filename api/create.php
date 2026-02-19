<?php
require_once __DIR__ . "/db.php";

header("Content-Type: application/json");
header("Access-Control-Allow-Origin: *");
header("Access-Control-Allow-Methods: POST, OPTIONS");
header("Access-Control-Allow-Headers: Content-Type");

if ($_SERVER["REQUEST_METHOD"] === "OPTIONS") {
    exit;
}

if ($_SERVER["REQUEST_METHOD"] !== "POST") {
    http_response_code(405);
    echo json_encode(["error" => "Method Not Allowed"]);
    exit;
}

$input = file_get_contents("php://input");
$body = json_decode($input, true);

if (!$body) {
    http_response_code(400);
    echo json_encode(["error" => "Invalid JSON"]);
    exit;
}

$id = $body["id"] ?? null;
$encryptedData = $body["encryptedData"] ?? null;
$expiresIn = $body["expiresIn"] ?? 3600;
$burnAfterRead = $body["burnAfterRead"] ?? false;
$hasPassword = $body["hasPassword"] ?? false;

if (!$id || !is_string($id) || strlen($id) < 16) {
    http_response_code(400);
    echo json_encode(["error" => "Invalid ID"]);
    exit;
}

if (!$encryptedData || !isset($encryptedData["iv"]) || !isset($encryptedData["data"])) {
    http_response_code(400);
    echo json_encode(["error" => "Invalid encrypted data format"]);
    exit;
}

$ttl = min(intval($expiresIn), 2592000);
$expiresAt = time() + $ttl;

$db = Database::get();
$stmt = $db->prepare("INSERT INTO pastes (id, data, created, expires_at, burn_after_read, has_password) VALUES (:id, :data, :created, :expires_at, :burn_after_read, :has_password)");

try {
    $stmt->execute([
        ":id" => $id,
        ":data" => json_encode($encryptedData),
        ":created" => time() * 1000,
        ":expires_at" => $expiresAt,
        ":burn_after_read" => (int)$burnAfterRead,
        ":has_password" => (int)$hasPassword
    ]);

    $protocol = isset($_SERVER["HTTPS"]) && $_SERVER["HTTPS"] === "on" ? "https" : "http";
    $host = $_SERVER["HTTP_HOST"];
    
    echo json_encode([
        "success" => true,
        "id" => $id,
        "expiresIn" => $ttl,
        "hasPassword" => (bool)$hasPassword,
        "url" => "$protocol://$host/#$id"
    ]);
} catch (PDOException $e) {
    http_response_code(500);
    echo json_encode(["error" => "Failed to save paste", "message" => $e->getMessage()]);
}
