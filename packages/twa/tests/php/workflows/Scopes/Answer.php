<?php

declare(strict_types=1);

namespace App\Scopes;

enum Answer: string
{
    case Accepted = 'accepted';
    case Declined = 'declined';
}
