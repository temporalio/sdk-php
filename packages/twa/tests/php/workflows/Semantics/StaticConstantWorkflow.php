<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class Notice
{
    protected const ACTIVITY = 'notify';

    public function send()
    {
        return Workflow::executeActivity(static::ACTIVITY, [], ActivityOptions::new()->withStartToCloseTimeout(5));
    }
}

final class LoudNotice extends Notice
{
    protected const ACTIVITY = 'shout';
}

#[WorkflowInterface]
final class StaticConstantWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield (new LoudNotice())->send();
    }
}
