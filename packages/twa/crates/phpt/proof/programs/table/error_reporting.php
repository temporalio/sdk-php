<?php
function b() { return error_reporting(); } error_reporting(E_WARNING); echo @strlen(@b());
