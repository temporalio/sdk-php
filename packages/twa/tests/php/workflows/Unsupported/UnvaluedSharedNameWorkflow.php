<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[ActivityInterface]
interface FloatReading
{
    #[ActivityMethod('reading')]
    public function reading(): float;
}

#[ActivityInterface]
interface IntReading
{
    #[ActivityMethod('reading')]
    public function reading(): int;
}

#[WorkflowInterface]
final class UnvaluedSharedNameWorkflow
{
    #[WorkflowMethod('UnvaluedSharedName')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        yield Workflow::newActivityStub(FloatReading::class, $options)->reading();

        return yield Workflow::newActivityStub(IntReading::class, $options)->reading();
    }
}
