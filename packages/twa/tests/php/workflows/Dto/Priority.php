<?php

declare(strict_types=1);

namespace App\Dto;

enum Priority: string
{
    case Low = 'low';
    case High = 'high';
}
