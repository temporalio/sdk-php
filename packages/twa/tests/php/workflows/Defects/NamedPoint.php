<?php

declare(strict_types=1);

namespace App\Defects;

final class NamedPoint
{
    public function __construct(public int $x = 0, public int $y = 0)
    {
    }
}
