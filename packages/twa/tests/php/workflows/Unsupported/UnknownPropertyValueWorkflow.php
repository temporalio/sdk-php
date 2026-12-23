<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownPropertyValueWorkflow
{
    private string $label = '';

    #[WorkflowMethod]
    public function run(bool $flag)
    {
        $this->label = \json_decode('"paid"');

        return $this->label;
    }

}
