<?php
spl_autoload_register(function ($c) { throw new Exception($c); }); try { class Y extends X {} } catch (Exception $e) { echo 1; } try { class Y extends X {} } catch (Exception $e) { echo 1; }
