<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedConstantWorkflow
{
    private const int LIMIT = 'ten';

    #[WorkflowMethod]
    public function run(bool $flag)
    {
        return self::LIMIT;
    }

}
