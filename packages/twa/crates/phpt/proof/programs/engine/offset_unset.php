<?php
$a = [1]; try { unset($a[[]]); } catch (TypeError $e) { echo 1; }
