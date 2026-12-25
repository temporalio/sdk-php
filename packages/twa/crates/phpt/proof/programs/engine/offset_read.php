<?php
$a = [1]; try { $x = $a[[]]; } catch (TypeError $e) { echo 1; }
