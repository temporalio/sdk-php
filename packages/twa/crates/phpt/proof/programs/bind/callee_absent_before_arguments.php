<?php
class C { private function p() {} }
try { (new C)->p(print('a')); } catch (Error $e) { echo 1; }
