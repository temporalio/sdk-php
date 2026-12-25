<?php
set_error_handler(function () { throw new Exception; }); try { $a = $b instanceof X; } catch (Exception $e) { echo 1; } try { throw $c; } catch (Exception $e) { echo 2; }
