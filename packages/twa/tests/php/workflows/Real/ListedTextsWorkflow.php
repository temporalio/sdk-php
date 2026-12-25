<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ListedTextsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Shop::activities()->report($this->texts([2, 'a'], is_string(...))[1]);
    }

    private function texts(array $names, callable $check): array
    {
        return array_filter($names, $check);
    }
}
