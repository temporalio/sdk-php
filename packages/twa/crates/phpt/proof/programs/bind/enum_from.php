<?php
enum E: int { case A = 1; } try { E::from("bar"); } catch (TypeError $e) { echo 1; }
