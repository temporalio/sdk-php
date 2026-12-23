<?php

declare(strict_types=1);

namespace App\Semantics {
    use Temporal\Workflow\WorkflowInterface;
    use Temporal\Workflow\WorkflowMethod;

    const SHARED_NAME = 1;

    #[WorkflowInterface]
    final class NamespacedConstantWorkflow
    {
        #[WorkflowMethod('NamespacedConstant')]
        public function run()
        {
            return SHARED_NAME;
        }
    }
}

namespace App\Other {
    const SHARED_NAME = 2;
}
