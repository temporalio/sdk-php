<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;

trait GreetingStubs
{
    private ActivityProxy|Activities $activities;

    private function stub(): ActivityProxy|Activities
    {
        return Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    private function greet(string $name): \Generator
    {
        return yield $this->activities->composeGreeting('Hello', $name);
    }
}
