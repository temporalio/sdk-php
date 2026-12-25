<?php

declare(strict_types=1);

namespace Greetings;

use Temporal\Activity\LocalActivityInterface;

#[LocalActivityInterface]
interface LocalGreeter
{
    public function greet(string $name, string $title = 'Dr'): string;
}
