<?php
set_error_handler(function () { $GLOBALS['a'] = 8; return true; }); $a = 'a'; var_dump($a[$b]);
