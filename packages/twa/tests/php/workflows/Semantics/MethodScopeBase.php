<?php

declare(strict_types=1);

namespace App\Semantics;

abstract class MethodScopeBase
{
    use MethodScopeTrait;

    public static function number()
    {
        return 1;
    }
}
