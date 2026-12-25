<?php

declare(strict_types=1);

namespace App\Semantics;

trait MethodScopeTrait
{
    public function first()
    {
        return self::number();
    }
}
