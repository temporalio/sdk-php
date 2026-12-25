<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AsyncGreetingWorkflow
{
    private $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()->withScheduleToCloseTimeout(10),
        );
    }

    #[WorkflowMethod('AsyncGreeting')]
    public function greet(string $name): \Generator
    {
        $first = Workflow::async(
            function () use ($name) {
                $hello = yield $this->activities->composeGreeting('Hello', $name);
                $bye = yield $this->activities->composeGreeting('Bye', $name);

                return $hello . '; ' . $bye;
            },
        );
        $second = Workflow::async(
            function () use ($name) {
                $hello = yield $this->activities->composeGreeting('Hola', $name);
                $bye = yield $this->activities->composeGreeting('Chao', $name);

                return $hello . '; ' . $bye;
            },
        );

        return (yield $first) . "\n" . (yield $second);
    }
}
