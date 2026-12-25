<?php
$e = new Exception("a"); $e->__construct("b"); echo $e->getMessage();
