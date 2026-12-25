<?php
$a = [1]; try { isset($a[[]]); } catch (TypeError $e) { echo 1; }
