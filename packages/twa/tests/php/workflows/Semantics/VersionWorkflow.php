<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VersionWorkflow
{
    #[WorkflowMethod('Version')]
    public function run()
    {
        $version = yield Workflow::getVersion('step', Workflow::DEFAULT_VERSION, 2);
        if ($version === 2) {
            yield Workflow::timer(1);
        }

        return $version;
    }
}
