<?php
set_error_handler(function () { global $n; $n = 5; }); class A { #[\Deprecated] const B = 1; } $n = 1; echo A::B; echo $n;
