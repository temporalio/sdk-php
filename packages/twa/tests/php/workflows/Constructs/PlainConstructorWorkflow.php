<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PlainConstructorWorkflow
{
    /** @var HelloActivities */
    private object $activities;

    public function __construct(?HelloActivities $activities = null)
    {
        $this->activities = $activities ?? Workflow::newActivityStub(HelloActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod('PlainConstructor')]
    public function run(array $input)
    {
        return yield $this->activities->compose($input['name']);
    }
}
