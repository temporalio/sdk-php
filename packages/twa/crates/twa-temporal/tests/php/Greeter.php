<?php

declare(strict_types=1);

namespace Greetings;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Common\MethodRetry;

#[ActivityInterface(prefix: 'greeter.')]
interface Greeter
{
    public function greet(string $name, string $title = 'Dr', int $times = 1): string;

    #[ActivityMethod('bye')]
    #[MethodRetry(maximumAttempts: 3)]
    public function dismiss(string $name): bool;
}
