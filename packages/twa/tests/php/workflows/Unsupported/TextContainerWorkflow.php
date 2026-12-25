<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TextContainerWorkflow
{
    private string $label = 'ab';

    #[WorkflowMethod]
    public function run(bool $flag)
    {
        $this->label[0] = 'x';

        return $this->label;
    }
}
