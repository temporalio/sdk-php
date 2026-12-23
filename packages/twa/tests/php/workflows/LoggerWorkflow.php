<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoggerWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(Activities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('Logger')]
    public function run(string $name)
    {
        Workflow::getLogger()->info('start', ['name' => $name]);
        $logger = Workflow::getLogger();
        $logger->debug(\sprintf('got %s', yield $this->activities->composeGreeting('Hello', $name)));

        return $name;
    }
}
