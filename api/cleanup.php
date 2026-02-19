<?php
require_once __DIR__ . "/db.php";

Database::cleanup();

echo "Cleaned up expired pastes.";
