<?php

declare(strict_types=1);

namespace App\Constructs;

final class Position
{
    public float $angle;
    public ?float $speed;
    public float $length = 2.5;
    public int $width;
    public int $x;
}
