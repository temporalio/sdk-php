<?php
abstract class A {} try { new A(print('a')); } catch (Error $e) { echo 1; }
