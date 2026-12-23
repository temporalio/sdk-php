<?php

declare(strict_types=1);

namespace App\Semantics;

abstract class PropertyScopeBase
{
    public const VALUE = 1;

    protected int $value = self::VALUE;
}
