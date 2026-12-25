<?php
set_error_handler(function () { $GLOBALS['a'] = 8; }); $a = "a"; $c = $a[$b]; echo $a;
