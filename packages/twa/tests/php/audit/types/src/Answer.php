<?php

declare(strict_types=1);

namespace Example\Types;

enum Answer: string
{
    case Yes = 'yes';
    case No = 'no';
}
