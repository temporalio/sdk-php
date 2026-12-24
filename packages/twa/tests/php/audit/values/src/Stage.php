<?php

declare(strict_types=1);

namespace Example\Values;

enum Stage: string
{
    case Pending = 'pending';
    case Approved = 'approved';
}
