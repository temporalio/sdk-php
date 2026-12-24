<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityInterface;

#[ActivityInterface('Hello.')]
interface HelloActivities
{
    public function compose(string $name): string;
}
