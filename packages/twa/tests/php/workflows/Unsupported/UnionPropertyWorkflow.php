<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnionPropertyWorkflow
{
    private int|string $code = 0;

    #[WorkflowMethod]
    public function run(bool $flag)
    {
        $this->code = $flag ? 1 : null;

        return $this->code;
    }

}
