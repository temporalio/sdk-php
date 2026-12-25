<?php

declare(strict_types=1);

namespace App\Products;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NumberedVersionWorkflow
{
    #[WorkflowMethod('NumberedVersion')]
    public function run(int $last)
    {
        $versions = [];
        for ($round = 1; $round <= $last; ++$round) {
            $version = yield Workflow::getVersion('round-' . $round, Workflow::DEFAULT_VERSION, 1);
            $versions[] = $version;
            if ($version === Workflow::DEFAULT_VERSION) {
                yield Workflow::timer(1);
            }
        }

        return $versions;
    }
}
