<?php

declare(strict_types=1);

namespace App;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EarlyVersionWorkflow
{
    private ActivityProxy|Activities $activities;

    public function __construct()
    {
        $this->activities = Workflow::newActivityStub(
            Activities::class,
            ActivityOptions::new()->withStartToCloseTimeout(5),
        );
    }

    #[WorkflowMethod('MoneyTransfer')]
    public function transfer(string $from, string $to, string $reference, int $amount): \Generator
    {
        $version = yield Workflow::getVersion('X', Workflow::DEFAULT_VERSION, 1);
        if ($version === 1) {
            yield Workflow::timer(1);
        }
        yield $this->activities->withdraw($from, $reference, $amount);
        yield $this->activities->deposit($to, $reference, $amount);
        $later = yield Workflow::getVersion('X', Workflow::DEFAULT_VERSION, 1);
        if ($later !== 1) {
            yield Workflow::timer(1);
        }
    }
}
