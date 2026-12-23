<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DraftWorkflow
{
    private ActivityProxy|Counter $counter;

    public function __construct()
    {
        $this->counter = Workflow::newActivityStub(Counter::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod]
    public function run()
    {
        $folder = new Folder();
        $folder->main = new Draft();
        yield $this->counter->record([new Draft(), $folder]);

        return $folder;
    }
}
