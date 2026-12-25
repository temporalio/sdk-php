<?php
set_error_handler(function () { throw new Exception; }); try { echo $n; } catch (Exception $e) { echo 1; }
