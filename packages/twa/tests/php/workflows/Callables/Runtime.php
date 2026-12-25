<?php

declare(strict_types=1);

namespace App\Callables;

use Temporal\Activity\ActivityOptionsInterface;
use Temporal\Workflow;

final class Runtime
{
    private $stubs;

    private $timers;

    public function __construct(?callable $stubs = null, ?callable $timers = null)
    {
        $this->stubs = $stubs ?? [Workflow::class, 'newActivityStub'];
        $this->timers = $timers ?? Workflow::timer(...);
    }

    public function stub(string $interface, ActivityOptionsInterface $options): object
    {
        return ($this->stubs)($interface, $options);
    }

    public function timer(int $seconds): object
    {
        return ($this->timers)($seconds);
    }
}
