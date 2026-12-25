<?php
class A { const B = NOTHING; } try { new A; } catch (Error $e) { echo 1; }
