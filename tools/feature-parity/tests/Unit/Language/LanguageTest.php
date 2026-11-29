<?php

declare(strict_types=1);

namespace Temporal\FeatureParity\Tests\Unit\Language;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\FeatureParity\Language\Go;
use Temporal\FeatureParity\Language\Java;
use Temporal\FeatureParity\Language\Language;
use Temporal\FeatureParity\Language\Php;
use Temporal\FeatureParity\Language\Python;
use Temporal\FeatureParity\Language\TypeScript;
use Temporal\FeatureParity\Spec\Field;
use Temporal\FeatureParity\Spec\Rpc;

final class LanguageTest extends TestCase
{
    public static function languages(): iterable
    {
        yield 'php' => [
            new Php(),
            'GetWorkflowExecutionHistory',
            ['setWorkflowId', 'getWorkflowId', 'hasWorkflowId', 'clearWorkflowId'],
            ['Options', 'StartRequest_Options'],
        ];
        yield 'go' => [
            new Go(),
            'GetWorkflowExecutionHistory',
            ['WorkflowId', 'GetWorkflowId'],
            ['Options', 'StartRequest_Options'],
        ];
        yield 'java' => [
            new Java(),
            'getWorkflowExecutionHistory',
            [
                'setWorkflowId', 'getWorkflowId', 'hasWorkflowId', 'clearWorkflowId', 'addWorkflowId', 'addAllWorkflowId',
                'putWorkflowId', 'putAllWorkflowId', 'getWorkflowIdList', 'getWorkflowIdCount', 'getWorkflowIdMap',
                'getWorkflowIdOrBuilder', 'getWorkflowIdValue', 'setWorkflowIdValue',
            ],
            ['Options', 'StartRequest_Options'],
        ];
        yield 'python' => [
            new Python(),
            'get_workflow_execution_history',
            ['workflow_id'],
            ['Options', 'StartRequest_Options'],
        ];
        yield 'typescript' => [
            new TypeScript(),
            'getWorkflowExecutionHistory',
            ['workflowId'],
            ['Options', 'StartRequest_Options', 'IOptions'],
        ];
    }

    #[DataProvider('languages')]
    public function testTokens(Language $language, string $methodToken, array $accessorTokens, array $typeTokens): void
    {
        $rpc = new Rpc('WorkflowService', 'GetWorkflowExecutionHistory', false);
        $field = new Field('workflowservice.v1.StartRequest', 'StartRequest', 'workflow_id', 'workflowId', false);

        self::assertSame($methodToken, $language->methodToken($rpc));
        self::assertSame($accessorTokens, $language->accessorTokens($field));
        self::assertSame($typeTokens, \array_values($language->typeTokens('StartRequest.Options')));
    }
}
