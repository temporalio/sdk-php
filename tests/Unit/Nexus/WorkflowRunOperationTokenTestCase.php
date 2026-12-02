<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Nexus;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use Temporal\Nexus\Internal\WorkflowRunOperationToken;
use Temporal\Tests\Unit\AbstractUnit;

#[CoversClass(WorkflowRunOperationToken::class)]
final class WorkflowRunOperationTokenTestCase extends AbstractUnit
{
    public static function goldenVectors(): array
    {
        return [
            'sample-style' => [
                'namespace' => 'my-target-namespace',
                'workflowId' => 'my-workflow-id',
                'expected' => 'eyJ0IjoxLCJucyI6Im15LXRhcmdldC1uYW1lc3BhY2UiLCJ3aWQiOiJteS13b3JrZmxvdy1pZCJ9',
            ],
            'short' => [
                'namespace' => 'default',
                'workflowId' => 'abc',
                'expected' => 'eyJ0IjoxLCJucyI6ImRlZmF1bHQiLCJ3aWQiOiJhYmMifQ',
            ],
            'special-chars-in-ns' => [
                'namespace' => 'ns-with/special.chars',
                'workflowId' => 'wid-1234',
                'expected' => 'eyJ0IjoxLCJucyI6Im5zLXdpdGgvc3BlY2lhbC5jaGFycyIsIndpZCI6IndpZC0xMjM0In0',
            ],
            'both-empty' => [
                'namespace' => '',
                'workflowId' => '',
                'expected' => 'eyJ0IjoxLCJucyI6IiIsIndpZCI6IiJ9',
            ],
        ];
    }

    #[DataProvider('goldenVectors')]
    public function testEncodeMatchesGoReference(string $namespace, string $workflowId, string $expected): void
    {
        self::assertSame($expected, WorkflowRunOperationToken::generate($namespace, $workflowId));
    }

    public function testRoundtripWorkflowIdAndNamespace(): void
    {
        $token = WorkflowRunOperationToken::generate('ns-A', 'wf-42');
        $decoded = WorkflowRunOperationToken::load($token);

        self::assertSame('ns-A', $decoded->namespace);
        self::assertSame('wf-42', $decoded->workflowId);
    }

    public static function invalidTokens(): iterable
    {
        yield 'empty' => ['', 'invalid workflow run token: token is empty'];
        yield 'bad base64' => ['!!!not-base64!!!', 'failed to decode token'];
        yield 'not json' => [self::encode('not-json'), 'failed to unmarshal workflow run operation token: Syntax error'];
        yield 'wrong type' => [self::encode('{"t":2,"ns":"x","wid":"y"}'), 'invalid workflow token type: 2, expected: 1'];
        yield 'missing workflow id' => [
            self::encode('{"t":1,"ns":"x"}'),
            'invalid workflow run token: missing workflow ID (wid)',
        ];
        yield 'non-zero version' => [
            self::encode('{"v":2,"t":1,"ns":"x","wid":"y"}'),
            'invalid workflow run token: unsupported version 2',
        ];
    }

    #[DataProvider('invalidTokens')]
    public function testLoadRejectsInvalidToken(string $token, string $message): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage($message);
        WorkflowRunOperationToken::load($token);
    }

    public function testLoadAcceptsExplicitVersionZero(): void
    {
        $decoded = WorkflowRunOperationToken::load(self::encode('{"v":0,"t":1,"ns":"x","wid":"y"}'));

        self::assertSame('x', $decoded->namespace);
        self::assertSame('y', $decoded->workflowId);
    }

    private static function encode(string $json): string
    {
        return \rtrim(\strtr(\base64_encode($json), '+/', '-_'), '=');
    }
}
