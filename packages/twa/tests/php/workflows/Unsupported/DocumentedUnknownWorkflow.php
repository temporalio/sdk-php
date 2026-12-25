<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DocumentedUnknownWorkflow
{
    #[WorkflowMethod]
    public function run($x)
    {
        /** @var int $value */
        $value = $x;
        if ($value > 1) {
            return 'yes';
        }

        return 'no';
    }
}
