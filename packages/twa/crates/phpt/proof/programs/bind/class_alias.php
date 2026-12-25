<?php
class A {} class_alias("A", "B"); $a = new A; var_dump($a instanceof B);
