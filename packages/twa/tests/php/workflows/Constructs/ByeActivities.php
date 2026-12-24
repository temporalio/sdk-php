<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface('Bye.')]
interface ByeActivities
{
    public function compose(string $name): string;
}
