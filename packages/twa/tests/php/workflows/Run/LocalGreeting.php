<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityMethod;
use Temporal\Activity\LocalActivityInterface;

#[LocalActivityInterface]
interface LocalGreeting
{
    #[ActivityMethod('greet')]
    public function greet(string $name): string;
}
