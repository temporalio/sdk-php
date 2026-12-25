<?php
class Foo {} try { throw new Foo; } catch (Foo $e) { echo 1; } catch (Error $e) { echo 2; }
