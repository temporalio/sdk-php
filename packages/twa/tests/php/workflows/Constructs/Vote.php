<?php

declare(strict_types=1);

namespace App\Constructs;

enum Vote: string
{
    case Up = 'up';
    case Down = 'down';
}
